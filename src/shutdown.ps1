$ErrorActionPreference = 'Stop'
$culture = [Globalization.CultureInfo]::InvariantCulture
$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$taskName = 'SleepyTimer apagado ' + $identity.User.Value
$source = 'SleepyTimer'
$mutex = [Threading.Mutex]::new($false, 'Global\' + $taskName)
$locked = $false

try {
    try {
        $locked = $mutex.WaitOne(5000)
    } catch [Threading.AbandonedMutexException] {
        $locked = $true
    }
    if (!$locked) { throw 'SleepyTimer task is busy.' }

    $service = New-Object -ComObject Schedule.Service
    $service.Connect()
    $folder = $service.GetFolder('\')
    $task = $null
    try {
        $task = $folder.GetTask($taskName)
    } catch {
        # HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND)
        if ($_.Exception.GetBaseException().HResult -ne -2147024894) { throw }
    }

    $deadline = 0L
    $duration = 0
    if ($null -ne $task) {
        $definition = $task.Definition
        if ($definition.RegistrationInfo.Source -ne $source) {
            throw 'The task name is already in use.'
        }
        if ($task.Enabled -and $task.NextRunTime -gt [DateTime]::Now) {
            $boundary = [DateTimeOffset]::Parse($definition.Triggers.Item(1).StartBoundary, $culture)
            $deadline = $boundary.ToUnixTimeSeconds()
            $duration = [int]::Parse($definition.RegistrationInfo.Description, $culture)
        }
    }

    switch ($env:SLEEPYTIMER_OPERATION) {
        'read' {}
        'start' {
            if ($deadline -eq 0) {
                $duration = [int]::Parse($env:SLEEPYTIMER_SECONDS, $culture)
                if ($duration -lt 1 -or $duration -gt 359940) { throw 'Invalid duration.' }
                if ($null -ne $task) { $folder.DeleteTask($taskName, 0) }

                $deadline = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() + $duration + 1
                $boundary = [DateTimeOffset]::FromUnixTimeSeconds($deadline)
                $definition = $service.NewTask(0)
                $definition.RegistrationInfo.Source = $source
                $definition.RegistrationInfo.Description = $duration.ToString($culture)
                $definition.Settings.DisallowStartIfOnBatteries = $false
                $definition.Settings.StopIfGoingOnBatteries = $false
                $definition.Settings.AllowDemandStart = $false
                $definition.Settings.DeleteExpiredTaskAfter = 'PT1M'
                $definition.Settings.ExecutionTimeLimit = 'PT2M'

                $trigger = $definition.Triggers.Create(1) # TASK_TRIGGER_TIME
                $trigger.StartBoundary = $boundary.UtcDateTime.ToString("yyyy-MM-dd'T'HH:mm:ss'Z'", $culture)
                $trigger.EndBoundary = $boundary.UtcDateTime.AddMinutes(1).ToString("yyyy-MM-dd'T'HH:mm:ss'Z'", $culture)
                $action = $definition.Actions.Create(0) # TASK_ACTION_EXEC
                $action.Path = Join-Path ([Environment]::SystemDirectory) 'shutdown.exe'
                $action.Arguments = '/s /t 0'

                # TASK_CREATE, TASK_LOGON_INTERACTIVE_TOKEN, current user
                $null = $folder.RegisterTaskDefinition($taskName, $definition, 2, $identity.Name, $null, 3)
            }
        }
        'cancel' {
            $expected = [long]::Parse($env:SLEEPYTIMER_DEADLINE, $culture)
            if ($deadline -ne 0 -and $deadline -eq $expected) {
                $folder.DeleteTask($taskName, 0)
                $deadline = 0L
                $duration = 0
            }
        }
        default { throw 'Unknown SleepyTimer task operation.' }
    }

    Write-Output ($deadline.ToString($culture) + ' ' + $duration.ToString($culture))
} finally {
    if ($locked) { $mutex.ReleaseMutex() }
    $mutex.Dispose()
    $identity.Dispose()
}

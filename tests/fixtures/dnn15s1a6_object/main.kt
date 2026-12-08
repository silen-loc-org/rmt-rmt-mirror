import java.util.concurrent.Callable
import java.util.concurrent.ExecutorService
import java.util.concurrent.TimeUnit

fun ExecutorService.tracing() =
    object : ExecutorService by this {
        override fun <T> submit(task: Callable<T>) =
            this@tracing.submit(Callable<T> { task.call() })

        override fun <T> submit(task: Runnable, result: T) =
            this@tracing.submit({ task.run() }, result)

        override fun <T> invokeAll(tasks: MutableCollection<out Callable<T>>) =
            invokeAll(tasks, 1L, TimeUnit.SECONDS)

        override fun <T> invokeAll(tasks: MutableCollection<out Callable<T>>, timeout: Long, unit: TimeUnit) =
            this@tracing.invokeAll(tasks.map { Callable { it.call() } }, timeout, unit)

        override fun <T> invokeAny(tasks: MutableCollection<out Callable<T>>) =
            invokeAny(tasks, 1L, TimeUnit.SECONDS)

        override fun <T> invokeAny(tasks: MutableCollection<out Callable<T>>, timeout: Long, unit: TimeUnit) =
            this@tracing.invokeAny(tasks.map { Callable { it.call() } }, timeout, unit)
    }

fun main() {}

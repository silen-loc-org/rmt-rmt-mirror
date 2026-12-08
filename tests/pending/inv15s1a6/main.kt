import java.util.concurrent.Callable
import java.util.concurrent.ExecutorService
import java.util.concurrent.TimeUnit

class Storage {
    fun current(): String = ""
    fun set(s: String) {}
}

fun <T> ExecutorService.tracedAll(storage: Storage, tasks: MutableCollection<out Callable<T>>, timeout: Long, unit: TimeUnit) =
    with(storage) {
        val initial = current()
        this@tracedAll.invokeAll(tasks.map {
            Callable {
                set(initial)
                it.call()
            }
        }, timeout, unit)
    }

fun main() {}

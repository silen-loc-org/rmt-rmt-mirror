import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

class Wrap(private val pool: ExecutorService) {
    fun plain(task: Runnable) = pool.submit(task)

    fun lambda(task: Runnable) = pool.submit { task.run() }
}

fun main() {
    val w = Wrap(Executors.newSingleThreadExecutor())
    w.plain { }
    w.lambda { }
}

import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

fun ExecutorService.logging(prefix: String) =
    object : ExecutorService by this {
        override fun execute(command: Runnable) {
            println(prefix)
            command.run()
        }
    }

fun main() {
    val pool = Executors.newSingleThreadExecutor()
    val wrapped = pool.logging("run")
    wrapped.execute { println("task") }
    wrapped.shutdown()
    pool.shutdown()
}

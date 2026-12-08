import java.util.concurrent.ExecutorService

interface Storage {
    fun current(): String
    fun set(value: String)
}

fun ExecutorService.wrap(storage: Storage) =
    object : ExecutorService by this {
        override fun execute(command: Runnable) = with(storage) {
            val initial = current()
            this@wrap.execute {
                set(initial)
                command.run()
            }
        }
    }

fun main() {
}

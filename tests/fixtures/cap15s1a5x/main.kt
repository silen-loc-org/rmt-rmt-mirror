import java.util.concurrent.ExecutorService

interface Storage {
    fun current(): String
    fun set(value: String)
}

fun wrap(target: ExecutorService, storage: Storage) =
    object : ExecutorService by target {
        override fun execute(command: Runnable) = with(storage) {
            val initial = current()
            target.execute {
                set(initial)
                command.run()
            }
        }
    }

fun main() {
}

import java.util.concurrent.CopyOnWriteArrayList

class Recorder : Iterable<String> {
    private val received = CopyOnWriteArrayList<String>()

    override fun iterator() = received.iterator()

    fun add(value: String) {
        received += value
    }
}

fun main() {
    val r = Recorder()
    r.add("a")
    println(r.joinToString())
}

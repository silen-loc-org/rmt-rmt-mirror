import java.io.Closeable

interface Resource : Closeable {
    val name: String
    val count: Int
    fun open(mode: String?): Resource
    fun describe(): String = name
}

class Logged(private val inner: Resource) : Resource by inner {
    override fun open(mode: String?): Resource = inner.open(mode)
}

class Task(val body: Runnable) : Runnable by body

fun main() {
    Task { println("run") }.run()
}

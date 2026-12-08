interface Box<T> {
    val value: T
    fun put(t: T): Box<T>
    fun all(): List<T>
}

class Strings(val inner: Box<String>) : Box<String> by inner

fun main() {
    println(Strings::class.java.name)
}

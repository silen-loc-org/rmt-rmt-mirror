class Events(out: (String) -> Unit) : (String) -> Unit by out

fun main() {
    val events: (String) -> Unit = Events { println(it) }
    events("x")
}

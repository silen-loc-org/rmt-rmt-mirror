interface Sink {
    fun put(s: String)
}

class Printer : Sink {
    override fun put(s: String) {
        println(s)
    }
}

class Wrapper(sink: Sink) : Sink by sink

fun main() {
    Wrapper(Printer()).put("hi")
}

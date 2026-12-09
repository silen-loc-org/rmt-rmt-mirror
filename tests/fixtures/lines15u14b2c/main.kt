interface Sink { fun put(s: String) }
class Console : Sink { override fun put(s: String) = println("> $s") }
class Logged(private val inner: Sink) : Sink by inner
fun main() { Logged(Console()).put("hi") }

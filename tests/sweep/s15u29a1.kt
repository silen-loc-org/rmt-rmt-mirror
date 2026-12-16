// Expression setters of type Unit: `= Unit` (no value), `= println(v)` (effect, then return), on a class and a top-level property.
class Counter {
    var hits: Int = 0
        set(v) = Unit
    var echo: Int = 0
        set(v) = println("echo $v")
    var label: String = ""
        set(v) = println("label " + v)
    var total: Long = 0L
        set(v) = Unit
}

var top: Int = 4
    set(v) = Unit

var shown: String = "s"
    set(v) = println("shown $v")

fun main() {
    val c = Counter()
    c.hits = 5
    c.echo = 7
    c.label = "a"
    c.total = 9L
    println(c.hits)
    println(c.echo)
    println(c.label)
    println(c.total)
    top = 3
    println(top)
    shown = "t"
    println(shown)
}

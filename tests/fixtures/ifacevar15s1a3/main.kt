interface Counter {
    var count: Int
    var label: String?
    val name: String
}

class Simple(override var count: Int, override var label: String?) : Counter {
    override val name: String get() = "simple"
}

fun main() {
    val c: Counter = Simple(1, null)
    c.count = c.count + 1
    c.label = "x"
    println(c.count)
    println(c.label)
}

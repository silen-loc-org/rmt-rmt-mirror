class Holder {
    lateinit var name: String

    fun set(v: String) {
        name = v
    }

    fun read(): String = name
}

lateinit var top: String

private lateinit var hidden: String

fun main() {
    val h = Holder()
    h.set("a")
    println(h.read())
    println(h.name)
    top = "t"
    println(top)
    hidden = "h"
    println(hidden)
}

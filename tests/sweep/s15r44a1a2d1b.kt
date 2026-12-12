private val fixed: String by lazy { println("init fixed"); "f" }
private val count: Int by lazy { 42 }
private val big: Long by lazy { 7L }

class Holder {
    fun show(): String = "h $fixed"
    fun n(): Int = count + 1
}

object Reader {
    fun read(): String = fixed + count
}

fun twice(s: String): String = s + s

fun main() {
    println("x $fixed")
    println(fixed)
    val local = fixed + "!"
    println(local)
    println(twice(fixed))
    println(count)
    println(Holder().show())
    println(Holder().n())
    println(Reader.read())
    run { println(fixed) }
    if (fixed == "f") println("same")
    println(big + 1L)
}

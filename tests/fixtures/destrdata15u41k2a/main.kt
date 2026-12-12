data class Parts(val a: String, val b: Int)

class Holder(val text: String) {
    fun viaLet(d: String): String {
        val (x, y) = d.length.let { Parts(d, it) }
        return x + y
    }

    fun viaRun(): String {
        val (p, q) = text.run { Pair(text, text.length) }
        return p + q
    }

    fun viaWith(d: String): String {
        val (x, y) = with(d) { Parts(this, length) }
        return x + y
    }
}

fun shapeB(d: String): String {
    val (x, y) = d.let { Parts(it, 3) }
    return x + y
}

fun shapeC(d: String): String {
    val (x, y) = d.let { Pair(it, it.length) }
    return x + y
}

fun shapeD(d: String): String {
    val (x, y) = d.length.let { Pair(d, it) }
    return x + y
}

fun pair(text: String): String {
    val (u, v) = text.split('.').run { Pair(this[0], this.size) }
    return u + v
}

fun make(): Pair<String, Int> = Pair("k", 3)

fun plain(): String {
    val (m, n) = make()
    return m + n
}

fun main() {
    val h = Holder("abc")
    println(h.viaLet("xyz"))
    println(h.viaRun())
    println(h.viaWith("w"))
    println(shapeB("b"))
    println(shapeC("c"))
    println(shapeD("d"))
    println(pair("1.2"))
    println(plain())
}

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

fun viaLetPair(d: String): String {
    val (x, y) = d.let { Pair(it, it.length) }
    return x + y
}

fun viaLetInt(d: String): String {
    val (x, y) = d.let { Parts(it, 3) }
    return x + y
}

fun pairRun(text: String): String {
    val (u, v) = text.split('.').run { Pair(this[0], this.size) }
    return u + v
}

fun main() {
    val h = Holder("abc")
    println(h.viaLet("xyz"))
    println(h.viaRun())
    println(h.viaWith("w"))
    println(viaLetPair("c"))
    println(viaLetInt("b"))
    println(pairRun("1.2"))
}

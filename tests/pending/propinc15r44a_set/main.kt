class Doubled {
    var n = 0
        set(v) { field = v * 2 }

    fun bump() {
        this.n++
        println(n++)
    }
}

fun main() {
    val d = Doubled()
    d.n++
    println(d.n++)
    println(++d.n)
    d.bump()
    println(d.n)
}

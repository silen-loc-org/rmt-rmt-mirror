class Outer {
    companion object {
        var n = 0
        var big = 3L
        fun bump(): Int {
            n++
            return n
        }
        fun twice() {
            n++
            n--
            big++
            n += 2
            n = n * 2
        }
        fun step(): Int {
            val before = n++
            return ++n + before
        }
    }
}

fun main() {
    Outer.n++
    println(++Outer.n)
    val x = Outer.n++
    println(x)
    println(Outer.bump())
    Outer.twice()
    println(Outer.step())
    println(Outer.n)
    println(Outer.big)
}

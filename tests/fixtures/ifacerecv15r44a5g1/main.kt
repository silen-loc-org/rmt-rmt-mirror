fun make(): I.Companion = I.Companion

interface I {
    companion object {
        var n = 0
        fun inside(): Int {
            make().n++
            return ++make().n
        }
    }
}

fun main() {
    I.n++
    make().n++
    println(++make().n)
    val v = make().n++
    make().n += 2
    println(v)
    println(I.inside())
}

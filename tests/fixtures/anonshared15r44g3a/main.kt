interface S {
    fun go(): Int
}

fun counter(): S {
    var c = 0
    var big = 5L
    val o = object : S {
        override fun go(): Int {
            ++c
            c--
            val before = c++
            big++
            return ++c + before + (--c)
        }
    }
    return o
}

fun main() {
    println(counter().go())
}

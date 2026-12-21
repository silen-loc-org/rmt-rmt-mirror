object O {
    @JvmField var n = 0

    inline fun bump() {
        n++
        --n
        n--
        ++n
    }

    fun use(): Int {
        n += 2
        return n
    }
}

fun main() {
    println(O.use())
}

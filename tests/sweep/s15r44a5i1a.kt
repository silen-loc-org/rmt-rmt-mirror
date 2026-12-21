class Num(val v: Int) {
    operator fun inc(): Num = Num(v + 1)
}

class Holder {
    companion object {
        private lateinit var n: Num
        val show: Int
            get() {
                n = Num(3)
                n++
                return n.v
            }
    }

    fun peek(): Int = show
}

fun main() {
    println(Holder.Companion.show)
    println(Holder().peek())
}

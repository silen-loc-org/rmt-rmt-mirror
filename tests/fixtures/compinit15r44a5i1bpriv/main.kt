class Num(val v: Int) {
    operator fun inc(): Num = Num(v + 1)
}

class Holder {
    companion object {
        private var n: Num
        init {
            n = Num(3)
        }

        fun bump() {
            n++
        }

        fun rd(): Int = n.v

        fun set(x: Num) {
            n = x
        }
    }
}

fun main() {
    Holder.Companion.bump()
    println(Holder.Companion.rd())
    Holder.Companion.set(Num(5))
    println(Holder.Companion.rd())
}

class Num(val v: Int) {
    operator fun inc(): Num = Num(v + 1)
    operator fun dec(): Num = Num(v - 1)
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

    fun outerRead(): Int = Companion.rd()
}

class Pub {
    companion object {
        var m: Num
        init {
            m = Num(7)
        }

        fun pre(): Num = ++m

        fun stmt() {
            m--
        }
    }
}

fun main() {
    Holder.Companion.bump()
    println(Holder.Companion.rd())
    Holder.Companion.set(Num(5))
    println(Holder().outerRead())
    println(Pub.pre().v)
    Pub.stmt()
    println(Pub.m.v)
}

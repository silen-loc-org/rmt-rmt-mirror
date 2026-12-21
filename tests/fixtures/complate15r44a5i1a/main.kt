class Num(val v: Int) {
    operator fun inc(): Num = Num(v + 1)
    operator fun dec(): Num = Num(v - 1)
}

class Holder {
    companion object {
        private lateinit var n: Num

        fun set(x: Num) {
            n = x
        }

        fun pre(): Num = ++n

        fun post(): Num = n++

        fun stmt() {
            n++
        }

        fun rd(): Int = n.v
    }

    fun outerRead(): Int = n.v

    fun outerInc(): Num {
        n++
        return n
    }
}

fun main() {
    Holder.Companion.set(Num(1))
    println(Holder.Companion.pre().v)
    println(Holder.Companion.post().v)
    Holder.Companion.stmt()
    println(Holder.Companion.rd())
    println(Holder().outerRead())
    println(Holder().outerInc().v)
}

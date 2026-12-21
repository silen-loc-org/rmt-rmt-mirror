class Num(val v: Int) {
    operator fun inc(): Num = Num(v + 1)
    operator fun dec(): Num = Num(v - 1)
}

class Holder {
    companion object {
        var n: Num
        init {
            n = Num(3)
        }

        fun pre(): Num = ++n

        fun post(): Num = n++

        fun stmt() {
            n--
        }
    }

    fun outerRead(): Int = n.v

    fun outerInc(): Num {
        n++
        return n
    }
}

fun main() {
    println(Holder.Companion.pre().v)
    println(Holder.Companion.post().v)
    Holder.Companion.stmt()
    println(Holder().outerRead())
    println(Holder().outerInc().v)
}

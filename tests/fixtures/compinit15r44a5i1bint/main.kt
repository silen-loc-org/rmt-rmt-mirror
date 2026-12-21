class Holder {
    companion object {
        private var n: Int
        init {
            n = 3
        }

        fun bump(): Int {
            n++
            return n
        }

        fun pre(): Int = ++n

        fun post(): Int = n++

        fun rd(): Int = n
    }
}

fun main() {
    println(Holder.Companion.bump())
    println(Holder.Companion.pre())
    println(Holder.Companion.post())
    println(Holder.Companion.rd())
}

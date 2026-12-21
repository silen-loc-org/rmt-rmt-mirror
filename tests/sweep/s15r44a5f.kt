// Extension properties in a companion: a public getter on a String, a nullable String receiver, an Int receiver, a
// class receiver, a private one that the companion's own function reads (invokespecial), and reads from another
// class through `with(Holder)`.
class Num(val v: Int)

class Holder {
    companion object {
        val String.twice: String get() = this + this
        val String?.len: Int get() = this?.length ?: 0
        val Int.double: Int get() = this * 2
        val Num.big: Boolean get() = v > 10
        private val String.shout: String get() = this + "!"

        fun both(s: String): String = s.twice + s.shout
    }
}

fun main() {
    with(Holder) {
        println("ab".twice)
        println((null as String?).len)
        println(4.double)
        println(Num(12).big)
        println("x".len)
    }
    println(Holder.both("c"))
}

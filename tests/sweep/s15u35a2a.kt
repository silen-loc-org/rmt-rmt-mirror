// Local delegated properties (`by lazy`) in member functions of a class, a nested class, and an object.
class Box(val seed: Int) {
    fun total(): Int {
        val doubled by lazy { seed * 2 }
        val label by lazy { "box$seed" }
        return doubled + label.length
    }

    fun text(): String {
        val s by lazy { "t" + seed }
        return s + "!"
    }

    class Inner(val k: Int) {
        fun value(): Long {
            val big by lazy { k.toLong() * 1000L }
            return big
        }
    }
}

object Holder {
    fun pick(flag: Boolean): String {
        val chosen by lazy { if (flag) "yes" else "no" }
        return chosen
    }
}

fun main() {
    val b = Box(4)
    println(b.total())
    println(b.text())
    println(Box.Inner(7).value())
    println(Holder.pick(true))
    println(Holder.pick(false))
}

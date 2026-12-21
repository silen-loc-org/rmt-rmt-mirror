// Companion extension vals whose receivers have type arguments (`List<String>`, `Map<String, Int>`, `List<*>`),
// called from the companion, from a member of the class, and on a value built in the call.
class Holder {
    companion object {
        val List<String>.first2: String get() = this[0]

        val Map<String, Int>.total: Int get() = values.sum()

        val List<*>.count2: Int get() = size + 1

        fun pick(xs: List<String>): String = xs.first2 + "/" + xs.size

        fun sum(): Int {
            val m = mapOf("x" to 1, "y" to 2)
            val l = listOf<Any?>(1, 2, 3)
            return m.total + l.count2
        }
    }

    fun go(): String = listOf("p", "q").first2 + mapOf("z" to 7).total
}

fun main() {
    println(Holder.pick(listOf("a", "b")))
    println(Holder.sum())
    println(Holder().go())
}

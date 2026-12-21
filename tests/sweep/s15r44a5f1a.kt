// Companion extension vars with a receiver that has type arguments (`List<String>`, `Map<String, Int>`), a receiver
// with no type arguments (`String`) and a nullable receiver (`List<String>?`), called from the companion, from a member
// of the class, and in a compound assignment.
class Holder {
    companion object {
        var List<String>.lastOr: String
            get() = this[size - 1]
            set(value) { println(value) }

        var String.label: String
            get() = this + "!"
            set(value) { println(value) }

        var Map<String, Int>.total: Int
            get() = values.sum()
            set(value) { println(value) }

        var List<String>?.lastNull: String?
            get() = this?.last()
            set(value) { println(value) }

        fun run(): String {
            val l = listOf("a", "b")
            l.lastOr = "x"
            val s = "a"
            s.label = "y"
            val m = mapOf("x" to 1)
            m.total = 5
            m.total += 2
            val n: List<String>? = listOf("p")
            n.lastNull = "z"
            return l.lastOr + s.label + m.total + n.lastNull
        }
    }

    fun go(): String {
        val l = listOf("q")
        l.lastOr = "w"
        return l.lastOr + "q".label
    }
}

fun main() {
    println(Holder.run())
    println(Holder().go())
}

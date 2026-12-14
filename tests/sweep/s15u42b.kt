// A private constructor with defaults (a value class parameter marks it), and break / continue inside call
// arguments: the receiver and the earlier arguments are on the stack, and a Long argument is two words.
@JvmInline
value class Email(val address: String)

class Box(val to: Email, val priority: Int = 0, val tag: Long = 5L) {
    override fun toString(): String = "${to.address}/$priority/$tag"
}

fun <T> chain(vararg xs: T?): List<T> {
    val out = ArrayList<T>()
    for (x in xs) out.add(x ?: continue)
    return out
}

fun pair(a: Long, b: String?): String = "$a:$b"

fun main() {
    println(Box(Email("a")))
    println(Box(Email("b"), 2))
    println(Box(Email("c"), tag = 9L))
    println(chain(1, null, 3))
    println(chain<String>(null, "x"))
    val names = ArrayList<String>()
    for (s in listOf<String?>("p", null, "q")) {
        names.add(s ?: break)
    }
    println(names)
    var n = 0
    for (i in 0 until 4) {
        println(pair(i.toLong(), if (i == 2) continue else "v$i"))
        n++
    }
    println(n)
}

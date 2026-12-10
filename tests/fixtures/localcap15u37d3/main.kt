// Row 15u37d3: a local class whose members read locals of its function. kotlinc adds a `final synthetic`
// field for each captured local that a member reads, and a constructor parameter for each captured local
// (before the declared ones; the field is stored before the superclass call); the call site passes the locals.
fun scale(items: List<String>, k: Int): Int {
    val z = 5
    class A(val n: Int) {
        fun g(): Int = n + z + items.size
        fun h(): Int = k * 2
    }
    return A(3).g() + A(2).h()
}

fun main() {
    println(scale(listOf("a", "b"), 4))
}

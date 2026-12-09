// `Array(n, bx::f)`: a bound reference to a member of a `val` local with a non-null type. kotlinc reads the receiver
// in place on each index (`aload; iload; invokevirtual Box.f`), with no null check. Derived from kotlinc output.
class Box(val k: Int) {
    fun f(i: Int): Int = i + k
}

fun bound(): Int {
    val bx = Box(4)
    val a = Array(3, bx::f)
    return a[2]
}

fun main() {
    println(bound())
}

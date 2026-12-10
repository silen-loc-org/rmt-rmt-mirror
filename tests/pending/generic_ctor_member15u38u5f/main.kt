// Row 15u38u5f: a member read of a generic class's constructor call (`W<Int>(3).v`) keeps the type parameter; not inner-specific.
class W<V>(val v: V)

fun wrap(): Int = W<Int>(3).v

fun main() {
    println(wrap())
}

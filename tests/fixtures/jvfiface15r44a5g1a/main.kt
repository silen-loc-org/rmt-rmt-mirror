// Accepted `@JvmField` in an interface's companion (row 15r44a5g1a): every property of the companion is a
// public final val with @JvmField, so kotlinc accepts it. A plain var in the companion of an interface, or a
// @JvmField var, is rejected (see the rejection test in crates/kt_front/src/tests.rs).
interface I {
    companion object {
        @JvmField
        val x = 1

        @JvmField
        val y: String = "b"

        fun f(): Int = x + 2
    }
}

class C : I

fun main() {
    println(I.x)
    println(I.y)
    println(I.f())
}

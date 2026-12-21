// Accepted `@JvmField` shapes (row 15r44a5g1b): a class companion member, and an interface companion whose
// properties are all public final vals. kotlinc 2.4.21 accepts each (probes v8, z); the rejected shapes (open,
// override, private, custom accessor, lateinit, const, delegate, value class, multifile facade, interface
// companion with a plain val) are in the rejection test in crates/kt_front/src/tests.rs.
class Holder {
    companion object {
        @JvmField
        val answer: Int = 42
    }
}

interface Shape {
    companion object {
        @JvmField
        val sides: Int = 4

        @JvmField
        val corners: Int = 4
    }
}

fun main() {
    println(Holder.answer)
    println(Shape.sides + Shape.corners)
}

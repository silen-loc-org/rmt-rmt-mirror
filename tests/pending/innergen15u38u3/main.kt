// Row 15u38u3: an inner class of a generic class named by a member's result (`Outer<U>.In`): the outer type's arguments are not written yet.
class Outer<U>(val base: U) {
    inner class In(val k: Int) {
        fun show(): String = "$k"
    }

    fun make(): In = In(3)
}

fun main() {
    val o = Outer("s")
    println(o.make().show())
}

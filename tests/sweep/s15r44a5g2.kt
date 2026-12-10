// A companion function whose return type is its own companion class (row 15r44a5g2).
class C {
    companion object {
        fun comp(): C.Companion = this
        var n = 3
    }
}

fun main() {
    println(C.comp() === C.Companion)
    println(C.comp().hashCode() == C.Companion.hashCode())
    println(C.Companion.n)
}

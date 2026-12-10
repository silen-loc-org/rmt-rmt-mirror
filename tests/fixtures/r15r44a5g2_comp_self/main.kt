// A companion function whose return type is its own companion class.
class C {
    companion object {
        fun comp(): C.Companion = this
    }
}

fun main() {
    println(C.comp() === C.Companion)
}

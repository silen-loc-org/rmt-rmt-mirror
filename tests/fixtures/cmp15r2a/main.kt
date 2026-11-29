interface Body {
    companion object {
        @JvmField
        val EMPTY: String = "empty"
    }
}

fun main() {
    println(Body.EMPTY)
}

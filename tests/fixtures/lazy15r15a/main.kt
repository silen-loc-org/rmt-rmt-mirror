class Outer {
    companion object {
        operator fun invoke(): String = standard

        private val standard: String by lazy { "std" }
    }
}

fun main(args: Array<String>) {
    println(Outer())
}

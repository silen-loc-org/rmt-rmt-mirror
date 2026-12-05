interface Builder<IN, OUT> {
    fun required(name: String, description: String? = null): OUT
}

interface MultiBuilder<IN, OUT> : Builder<IN, List<OUT>>

class Impl<IN, OUT>(val value: OUT) : MultiBuilder<IN, OUT> {
    override fun required(name: String, description: String?): List<OUT> = listOf(value)
}

fun main() {
    val b: Builder<String, List<String>> = Impl<String, String>("a")
    println(b.required("x"))
}

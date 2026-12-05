interface Builder<IN, OUT> {
    fun required(name: String, description: String? = null): OUT
}

interface BiBuilder<IN, OUT> : Builder<IN, OUT> {
    override fun required(name: String, description: String?): OUT
}

interface MultiBuilder<IN, OUT> : BiBuilder<IN, List<OUT>>

open class Spec<IN, OUT>(val value: OUT) {
    open val multi: MultiBuilder<IN, OUT>? = null
}

open class BiSpec<IN, OUT>(value: OUT) : Spec<IN, OUT>(value) {
    override val multi = object : MultiBuilder<IN, OUT> {
        override fun required(name: String, description: String?): List<OUT> = listOf(value)
    }
}

class Holder {
    fun <OUT> make(value: OUT): BiSpec<String, OUT> = BiSpec(value)
}

inline fun <reified T : Any> Holder.build(value: T) = make(value)

fun main() {
    println(Holder().build("a").multi.required("x"))
}

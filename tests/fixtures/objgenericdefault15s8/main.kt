interface Injector<in IN, in OUT> {
    operator fun <R : OUT> invoke(value: IN, target: R): R
    fun <R : OUT> inject(value: IN, target: R): R = invoke(value, target)
    fun <NEXT : OUT> restrictInto(): Injector<IN, NEXT> = this
}

fun interface Extractor<in IN, out OUT> : (IN) -> OUT {
    override operator fun invoke(target: IN): OUT
    fun extract(target: IN): OUT = invoke(target)
    operator fun <R : IN> get(target: R) = extract(target)
}

interface InjectorExtractor<in IN, OUT> : Extractor<IN, OUT>, Injector<OUT, IN>

open class Msg(val text: String)

fun make(prefix: String) = object : InjectorExtractor<Msg, String> {
    override fun <R : Msg> invoke(value: String, target: R): R = target
    override fun invoke(target: Msg): String = prefix + target.text
}

fun main() {
    val l = make("a")
    println(l.extract(Msg("b")))
    println(l.inject("x", Msg("c")).text)
}

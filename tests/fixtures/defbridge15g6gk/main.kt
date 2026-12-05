class Fail : Exception()

fun interface Extractor<in IN, out OUT> : (IN) -> OUT {
    @Throws(Fail::class)
    override operator fun invoke(target: IN): OUT

    @Throws(Fail::class)
    fun extract(target: IN): OUT = invoke(target)

    operator fun <R : IN> get(target: R) = extract(target)

    fun <NEXT : IN> restrictFrom(): Extractor<NEXT, OUT> = this
}

open class Msg(val text: String)

open class Lens<out FINAL>(private val getLens: (Msg) -> FINAL) : Extractor<Msg, FINAL> {
    override operator fun invoke(target: Msg): FINAL = getLens(target)
}

fun main() {
    val lens = Lens { m: Msg -> m.text.length }
    println(lens.extract(Msg("abc")))
    println(lens[Msg("ab")])
}

interface Injector<in IN, in OUT> {
    operator fun <R : OUT> invoke(value: IN, target: R): R

    fun <R : OUT> inject(value: IN, target: R): R = invoke(value, target)

    operator fun <R : OUT> set(target: R, value: IN) = inject(value, target)
}

interface InjectorExtractor<in IN, OUT> : Extractor<IN, OUT>, Injector<OUT, IN>

class BiLens<FINAL>(
    get: (Msg) -> FINAL,
    private val setLens: (FINAL, Msg) -> Msg
) : InjectorExtractor<Msg, FINAL>, Lens<FINAL>(get) {
    @Suppress("UNCHECKED_CAST")
    override operator fun <R : Msg> invoke(value: FINAL, target: R): R = setLens(value, target) as R
}

fun bi() {
    val lens = BiLens({ m: Msg -> m.text }, { v: String, m: Msg -> Msg(v + m.text) })
    println(lens.inject("x", Msg("y")).text)
}

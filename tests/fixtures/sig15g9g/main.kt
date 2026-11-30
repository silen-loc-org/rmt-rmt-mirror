package p

class Weighted<T>(val range: T, val priority: Double)

data class PriorityList<T>(val ranges: List<Weighted<T>>)

fun <T> parse(s: String, parseValue: (String) -> T) =
    s.split(',')
        .map { Weighted(parseValue(it.trim()), 1.0) }
        .sortedByDescending { it.priority }
        .let(::PriorityList)

fun <T> PriorityList<T>.toHeader(rangeToHeader: (T) -> Pair<String, Map<String, String>>) =
    ranges.joinToString(",") { w -> rangeToHeader(w.range).first }

fun interface Cmp<in T> {
    fun cmp(t: T): Int
}

fun names(pairs: List<Pair<String, String>>, sizes: List<Int>, any: Cmp<Any>, text: Cmp<String>): List<String> =
    pairs.map { it.first } + sizes.map { it.toString() } + any.cmp(1).toString() + text.cmp("t").toString()

class LensSet<IN, in OUT>(private val setFn: (String, List<OUT>, IN) -> IN) {
    operator fun invoke(name: String) = { values: List<OUT>, target: IN -> setFn(name, values, target) }

    fun <NEXT> map(nextFn: (NEXT) -> OUT) = LensSet { a, b: List<NEXT>, c: IN -> setFn(a, b.map(nextFn), c) }
}

class BiDiMapping<IN, OUT>(val asOut: (IN) -> OUT, val asIn: (OUT) -> IN)

fun <T> csv(mapElement: BiDiMapping<String, T>) =
    BiDiMapping<String, List<T>>(
        { s -> s.split(",").map(mapElement.asOut) },
        { xs -> xs.joinToString(",") { mapElement.asIn(it) } },
    )

fun strings() = csv(BiDiMapping({ it }, { it }))

class Store {
    private val values = mutableMapOf<String, Any?>()

    @Suppress("UNCHECKED_CAST")
    operator fun <X> get(name: String): X? = values[name] as X?

    operator fun set(name: String, value: Any?) {
        values.put(name, value)
    }
}

class Req(val store: Store)

class Lens<IN, OUT>(val get: (IN) -> OUT, val set: (OUT, IN) -> IN)

object Keys {
    fun <T> optional(name: String) =
        Lens({ target -> target.store[name] }, { value: T?, target: Req -> target.store[name] = value; target })
}

fun pick(a: Boolean, b: Boolean): Int {
    var r = 0
    if (a) {
        if (b) r = 1
    } else {
        r = 2
    }
    return r
}

fun main() {
    val list = parse("a, b") { it.uppercase() }
    println(list.toHeader { it to emptyMap() })
    println(names(listOf("x" to "y"), listOf(1), Cmp<Any> { 0 }, Cmp<String> { it.length }))
    val set = LensSet<StringBuilder, String> { n, vs, sb ->
        sb.append(n)
        sb.append(vs)
        sb
    }
    println(set("k")(listOf("v"), StringBuilder()))
    println(set.map<Int> { it.toString() }("m")(listOf(3), StringBuilder()))
    val m = strings()
    println(m.asIn(m.asOut("q,r")))
    val lens = Keys.optional<String>("n")
    val req = lens.set("z", Req(Store()))
    println(lens.get(req))
    println(pick(true, false) + pick(false, true))
}

import java.util.Locale

class Spec<IN : Any, OUT : Any>(val get: (IN) -> OUT, val set: (OUT, IN) -> IN) {
    fun <NEXT : Any> mapWithNewMeta(nextIn: (OUT) -> NEXT, nextOut: (NEXT) -> OUT): Spec<IN, NEXT> =
        Spec({ nextIn(get(it)) }, { v, i -> set(nextOut(v), i) })
}

class BiDi<IN : Any, FINAL>(val get: (IN) -> FINAL, val set: (FINAL, IN) -> IN)

fun <IN : Any, OUT : Any> Spec<IN, OUT>.optional(): BiDi<IN, OUT?> =
    BiDi({ get(it) }, { v, i -> if (v == null) i else set(v, i) })

val header: Spec<String, String> = Spec({ it }, { v, i -> v + i })

val LANG = header.mapWithNewMeta(Locale::forLanguageTag, Locale::toLanguageTag).optional()

fun <R : Any, O : Any> negotiate(
    range: R,
    reportBy: BiDi<String, O?>,
    match: (R, O) -> Boolean,
    bindings: List<Pair<O, Int>>
): Int = bindings.count { match(range, it.first) }

fun contentLanguages(routes: List<Pair<Locale, Int>>, range: String) =
    negotiate(range, LANG, { r, o -> r == o.toLanguageTag() }, routes)

fun main() {
    println(contentLanguages(listOf(Locale.ENGLISH to 1), "en"))
}

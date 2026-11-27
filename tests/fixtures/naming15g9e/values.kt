@JvmInline
value class Name(val value: String)

class Lens<T>(val read: (String) -> T, val show: (T) -> String)

val NAME by lazyOf(Lens(::Name, { it.value }))

val NAMES by lazyOf(Lens({ s -> listOf(s, "b").map { t -> t.length }.size }, { n -> listOf(Name("a")).joinToString(transform = Name::value) + n }))

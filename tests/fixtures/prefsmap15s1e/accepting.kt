class PL<R>(val ranges: List<R>)

inline fun <R, O : Any, I> PL<R>.preferred(
    offered: List<O>,
    match: (R, I) -> Boolean,
    by: (O) -> I
): O? {
    ranges.forEach { qr ->
        offered.forEach { o ->
            if (match(qr, by(o))) return o
        }
    }
    return null
}

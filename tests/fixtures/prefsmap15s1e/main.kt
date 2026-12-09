fun <R : Any, I : Any> negotiate(
    acceptBy: (String) -> PL<R>?,
    report: (I) -> String,
    match: (R, I) -> Boolean,
    bindings: List<Pair<I, (String) -> String>>
): (String) -> String {
    return { request ->
        val selected = when (val priorityList = acceptBy(request)) {
            null -> bindings.first()
            else -> priorityList.preferred(bindings, match, { it.first })
        }

        val response = when (selected) {
            null -> "none"

            else -> {
                val (id, handler) = selected
                handler(request) + report(id)
            }
        }

        response.uppercase()
    }
}

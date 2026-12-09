fun a(p: Pair<String, Int>?): Int {
    return p?.let { it.second } ?: 0
}

fun b(p: Pair<String, Int>?): Int {
    return p?.second!!
}

fun c(p: Pair<String, Int>?): String {
    return p?.first ?: ""
}

fun d(p: Pair<String, Int>?): Int {
    return p?.let { it.second + 1 } ?: 0
}

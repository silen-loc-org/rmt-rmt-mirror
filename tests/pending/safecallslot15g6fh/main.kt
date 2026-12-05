package p

fun r(s: String): String? =
    if (s.contains('x') || s.contains('y')) {
        null
    } else {
        s.split('/').fold(emptyList<String>() as List<String>?) { acc, segment ->
            acc?.plus(segment)
        }?.joinToString("/")
    }

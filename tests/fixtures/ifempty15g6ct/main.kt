package p

fun get(s: String): List<String> = listOf(s)

fun lens(): (String) -> List<String> =
    {
        get(it).run {
            ifEmpty {
                throw IllegalStateException(
                    it
                )
            }
        }
    }

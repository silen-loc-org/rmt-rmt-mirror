fun all(xs: List<List<String>>): List<String> = xs.fold(listOf()) { acc, current -> acc.plus(current) }
